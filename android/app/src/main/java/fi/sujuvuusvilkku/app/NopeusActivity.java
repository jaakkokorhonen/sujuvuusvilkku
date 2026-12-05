package fi.sujuvuusvilkku.app;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.WindowManager;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * Nopeusrajoitusnäyttö lukitusnäytön päällä autoilun ajan, issue 25. Käyttäjä 5.12.2026:
 * "näytetään nopeusrajoitusnäyttö koko näytön kokoisena". Näyttölukko pysyy päällä:
 * setShowWhenLocked näyttää aktiviteetin lukitusnäytön päällä avaamatta lukkoa.
 * Rajoitus on juuri päättyneen autoilun segmentin kenttä nopeusrajoitus, käyttäjä 5.12.2026:
 * "Näytetään juuri päättyneen segmentin rajoitus". Värit issuen 25 mukaan, käyttäjä 5.12.2026:
 * "värit hyväksytään sellaisenaan".
 */
public class NopeusActivity extends Activity {
    private static final int RED = 0xFFE24B4A;
    private static final int OVER = 0xFFF09595;
    private static final int UNIT = 0xFFB4B2A9;

    /** Viimeisin tila, jotta uudelleen luotu näkymä näyttää saman. null on tuntematon. */
    private static Integer rajoitus;
    private static Integer nopeusKmh;
    private static NopeusActivity current;
    private static boolean on;

    private TextView sign;
    private TextView speed;
    private TextView over;

    /** Autoilu alkoi tai päättyi. */
    static synchronized void setOn(Context context, boolean value) {
        on = value;
        if (value) {
            if (current != null) return;
            Intent i = new Intent(context, NopeusActivity.class)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_NO_ANIMATION);
            context.startActivity(i);
        } else {
            rajoitus = null;
            nopeusKmh = null;
            if (current != null) current.finish();
        }
    }

    /** Uusi nopeus tai rajoitus. null jättää arvon ennalleen. */
    static synchronized void update(Integer newRajoitus, Integer newNopeusKmh) {
        if (newRajoitus != null) rajoitus = newRajoitus;
        if (newNopeusKmh != null) nopeusKmh = newNopeusKmh;
        NopeusActivity a = current;
        if (a != null) a.runOnUiThread(a::render);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        setShowWhenLocked(true);
        setTurnScreenOn(true);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);

        // Mitat näytön lyhyemmän sivun mukaan, jotta koko näkymä mahtuu myös vaakatilassa.
        android.util.DisplayMetrics dm = getResources().getDisplayMetrics();
        int w = Math.min(dm.widthPixels, dm.heightPixels);
        int signSize = (int) (w * 0.5);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setGravity(Gravity.CENTER);
        root.setBackgroundColor(Color.BLACK);

        sign = new TextView(this);
        sign.setGravity(Gravity.CENTER);
        sign.setTextColor(Color.BLACK);
        sign.setTypeface(Typeface.DEFAULT_BOLD);
        sign.setTextSize(TypedValue.COMPLEX_UNIT_PX, signSize * 0.4f);
        GradientDrawable circle = new GradientDrawable();
        circle.setShape(GradientDrawable.OVAL);
        circle.setColor(Color.WHITE);
        circle.setStroke((int) (signSize * 0.09), RED);
        sign.setBackground(circle);
        root.addView(sign, new LinearLayout.LayoutParams(signSize, signSize));

        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER);
        float big = w * 0.17f;
        speed = text(Color.WHITE, big);
        over = text(OVER, big);
        over.setPadding((int) (w * 0.04), 0, 0, 0);
        row.addView(speed);
        row.addView(over);
        LinearLayout.LayoutParams rowParams = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        rowParams.topMargin = (int) (w * 0.02);
        root.addView(row, rowParams);

        TextView unit = text(UNIT, w * 0.05f);
        unit.setText("km/h");
        unit.setTypeface(Typeface.DEFAULT);
        unit.setGravity(Gravity.CENTER);
        root.addView(unit);

        setContentView(root);
    }

    private TextView text(int color, float px) {
        TextView t = new TextView(this);
        t.setTextColor(color);
        t.setTypeface(Typeface.DEFAULT_BOLD);
        t.setTextSize(TypedValue.COMPLEX_UNIT_PX, px);
        return t;
    }

    private void render() {
        Integer r;
        Integer v;
        synchronized (NopeusActivity.class) {
            r = rajoitus;
            v = nopeusKmh;
        }
        sign.setText(r == null ? "" : String.valueOf(r));
        speed.setText(v == null ? "" : String.valueOf(v));
        // Ylitys nopeuden vieressä, käyttäjä 5.12.2026: "ei vaan esim +6 nopeusnäytön vieressä."
        boolean ylitys = r != null && v != null && v > r;
        over.setText(ylitys ? "+" + (v - r) : "");
        over.setVisibility(ylitys ? TextView.VISIBLE : TextView.GONE);
    }

    @Override
    protected void onResume() {
        super.onResume();
        synchronized (NopeusActivity.class) {
            current = this;
            if (!on) {
                finish();
                return;
            }
        }
        render();
    }

    @Override
    protected void onDestroy() {
        synchronized (NopeusActivity.class) {
            if (current == this) current = null;
        }
        super.onDestroy();
    }
}
