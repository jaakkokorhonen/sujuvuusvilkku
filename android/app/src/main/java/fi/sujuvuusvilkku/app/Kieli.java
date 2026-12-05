package fi.sujuvuusvilkku.app;

import android.content.Context;
import android.content.res.Configuration;

import java.util.Locale;

/**
 * Natiivitekstit käyttäjän valitsemalla kielellä, issue 12. Verkkonäkymä tallentaa valinnan Capacitorin
 * Preferencesiin avaimella kieli, ja se löytyy tiedostosta CapacitorStorage. Ilmoitukset syntyvät myös taustalla
 * ilman verkkonäkymää, joten kieli luetaan joka kerta tiedostosta. Ilman valintaa käytetään laitteen kieltä.
 * Savolla ei ole natiiviresursseja, joten savo käyttää suomea, kuten verkkonäkymässä puuttuvat savon tekstit.
 */
final class Kieli {
    static final String PREFS = "CapacitorStorage";
    static final String KEY = "kieli";

    private Kieli() {}

    static Context konteksti(Context c) {
        String kieli = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, null);
        if (kieli == null) return c;
        if (kieli.equals("fi-x-savo")) kieli = "fi";
        Configuration conf = new Configuration(c.getResources().getConfiguration());
        conf.setLocale(Locale.forLanguageTag(kieli));
        return c.createConfigurationContext(conf);
    }

    static String s(Context c, int id, Object... args) {
        return konteksti(c).getString(id, args);
    }
}
