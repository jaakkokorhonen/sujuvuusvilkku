package fi.sujuvuusvilkku.app;

import android.annotation.SuppressLint;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.os.IBinder;
import android.os.SystemClock;
import android.util.Log;

import com.google.mediapipe.tasks.audio.audioclassifier.AudioClassifier;
import com.google.mediapipe.tasks.audio.audioclassifier.AudioClassifierResult;
import com.google.mediapipe.tasks.audio.core.RunningMode;
import com.google.mediapipe.tasks.components.containers.AudioData;
import com.google.mediapipe.tasks.components.containers.Category;
import com.google.mediapipe.tasks.components.containers.ClassificationResult;
import com.google.mediapipe.tasks.components.containers.Classifications;
import com.google.mediapipe.tasks.core.BaseOptions;

import java.util.List;

/**
 * Mikrofonin etualapalvelu: äänen luokittelu (issue 18) ja äänen tallennus FLAC-muodossa (issue 19).
 *
 * Yksi AudioRecord, äänilähde MIC, mono, 16-bittinen, 16 kHz, syöttää molempia. Android ei lupaa kahdelle
 * kaappaajalle muuta kuin että "the other gets silence" (developer.android.com, sharing-audio-input). 16 kHz on
 * YAMNetin syöte, joten luokittelu saa saman datan ilman muunnosta. Äänilähde on MIC. Päätös 5.12.2026,
 * tietomalli.md, osio Äänitallenne.
 *
 * Etualapalvelun tyyppi on microphone. Android ei salli sen luomista taustalla: "you cannot create a `microphone`
 * foreground service while your app is in the background" (developer.android.com, fgs/restrictions-bg-start).
 */
public class MicrophoneService extends Service {

    static final String CLASSIFIER_TABLE = "audio_classifier";
    static final String RECORD_TABLE = "audio_record";
    private static final String TAG = "Mikrofoni";
    private static final String CHANNEL = "mikrofoni";
    private static final int NOTIFICATION_ID = 18;
    static final int AUDIO_SOURCE = MediaRecorder.AudioSource.MIC;
    static final int SAMPLE_RATE = 16000;
    /** YAMNetin syöte "1 x 15600" näytettä eli 0,975 s. Ikkunat eivät limity, issue 18. */
    static final int WINDOW = 15600;
    static final long WINDOW_MS = WINDOW * 1000L / SAMPLE_RATE;

    /** Käynnissä oleva palvelu, jotta keskeneräisiä tiedostoja ei poisteta kesken tallennuksen. */
    static volatile boolean running;

    private AudioClassifier classifier;
    private FlacRecorder recorder;
    private AudioRecord record;
    private Thread reader;
    private volatile boolean reading;

    static void start(Context context) {
        context.startForegroundService(new Intent(context, MicrophoneService.class));
    }

    static void stop(Context context) {
        context.stopService(new Intent(context, MicrophoneService.class));
    }

    @Override
    public IBinder onBind(Intent intent) { return null; }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (reading) return START_NOT_STICKY;
        try {
            startForeground(NOTIFICATION_ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE);
        } catch (RuntimeException e) {
            // SecurityException ilman lupaa RECORD_AUDIO tai taustalta käynnistettynä.
            Log.w(TAG, "startForeground", e);
            problem("mikrofoni", "rajoitettu", "nakyvyys", "luvat");
            stopSelf();
            return START_NOT_STICKY;
        }
        try {
            startCapture();
        } catch (RuntimeException e) {
            Log.w(TAG, "capture", e);
            problem("mikrofoni", "ei", "", null);
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    private static void problem(String lahde, String tila, String syy, String toiminto) {
        RaakadataCollector c = RaakadataPlugin.collector;
        if (c != null) c.ongelma(lahde, tila, syy, toiminto);
    }

    private static boolean enabled(String key) {
        RaakadataCollector c = RaakadataPlugin.collector;
        return c != null && c.enabled(key);
    }

    private Notification notification() {
        NotificationManager nm = getSystemService(NotificationManager.class);
        nm.createNotificationChannel(new NotificationChannel(CHANNEL, "Mikrofoni", NotificationManager.IMPORTANCE_LOW));
        return new Notification.Builder(this, CHANNEL)
            .setSmallIcon(getApplicationInfo().icon)
            .setContentTitle("Mikrofoni")
            .setContentText("Raakadata: äänen luokittelu ja äänitallenne puhelimeen")
            .setOngoing(true)
            .build();
    }

    @SuppressLint("MissingPermission")
    private void startCapture() {
        if (enabled(CLASSIFIER_TABLE)) {
            AudioClassifier.AudioClassifierOptions options = AudioClassifier.AudioClassifierOptions.builder()
                .setBaseOptions(BaseOptions.builder().setModelAssetPath("yamnet.tflite").build())
                .setRunningMode(RunningMode.AUDIO_STREAM)
                // Kaikki luokat, issue 18 päätös 2. Ohjeen mukaan -1 palauttaa kaikki, mutta 1.3.0 hylkää sen
                // ("If specified, maxResults must be > 0"), joten maxResults jätetään asettamatta. Ei categoryDenylist-listaa, päätös 3.
                .setResultListener(this::onResult)
                .setErrorListener(e -> Log.w(TAG, "classify", e))
                .build();
            classifier = AudioClassifier.createFromOptions(this, options);
        }
        record = new AudioRecord(AUDIO_SOURCE, SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT,
            Math.max(AudioRecord.getMinBufferSize(SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT), WINDOW * 4));
        if (record.getState() != AudioRecord.STATE_INITIALIZED) throw new IllegalStateException("AudioRecord 16 kHz");
        if (enabled(RECORD_TABLE)) recorder = new FlacRecorder(this, record, AUDIO_SOURCE, SAMPLE_RATE);
        record.startRecording();
        reading = true;
        running = true;
        reader = new Thread(this::readLoop, "mikrofoni");
        reader.start();
    }

    private void readLoop() {
        AudioData data = classifier == null ? null : AudioData.create(
            AudioData.AudioDataFormat.builder().setNumOfChannels(1).setSampleRate(SAMPLE_RATE).build(), WINDOW);
        short[] window = new short[WINDOW];
        long frames = 0;
        while (reading) {
            int read = 0;
            while (reading && read < WINDOW) {
                int n = record.read(window, read, WINDOW - read, AudioRecord.READ_BLOCKING);
                if (n < 0) { reading = false; break; }
                read += n;
            }
            if (read == 0) break;
            if (recorder != null) {
                try {
                    recorder.write(window, read, frames);
                } catch (RuntimeException e) {
                    Log.w(TAG, "flac", e);
                    problem("aanitallenne", "ei", "", null);
                    recorder = null;
                }
            }
            frames += read;
            if (data != null && read == WINDOW) {
                // Aikaleima on ikkunan alku käynnistyksestä mitattuna, jotta time lasketaan samalla kaavalla kuin
                // muissa tauluissa (issue 18). Ohjeen esimerkin uptimeMillis pysähtyy syväunen ajaksi.
                long start = SystemClock.elapsedRealtime() - WINDOW_MS;
                data.load(window);
                try {
                    classifier.classifyAsync(data, start);
                } catch (RuntimeException e) {
                    Log.w(TAG, "classifyAsync", e);
                }
            }
        }
        // Keskeneräinen tiedosto suljetaan ja tallennetaan, jotta pysäytys ei hukkaa viimeistä pätkää.
        if (recorder != null) {
            try { recorder.finish(); } catch (RuntimeException e) { Log.w(TAG, "flac finish", e); }
        }
    }

    private void onResult(AudioClassifierResult result) {
        RaakadataCollector c = RaakadataPlugin.collector;
        if (c == null || !c.enabled(CLASSIFIER_TABLE)) return;
        long nowMs = System.currentTimeMillis();
        long nowElapsed = SystemClock.elapsedRealtime();
        for (ClassificationResult cr : result.classificationResults()) {
            long ts = cr.timestampMs().orElse(result.timestampMs());
            long time = nowMs - (nowElapsed - ts);
            for (Classifications cl : cr.classifications()) {
                List<Category> cats = cl.categories();
                // Luokat tulevat todennäköisyyden mukaan laskevassa järjestyksessä. Ne lisätään käänteisesti, jotta
                // ikkunan viimeinen rivi, jonka Virta ja Viimeisimmät saavat, on todennäköisin luokka.
                for (int i = cats.size() - 1; i >= 0; i--) {
                    Category cat = cats.get(i);
                    ContentValues v = new ContentValues();
                    v.put("time", time);
                    v.put("timestampMs", ts);
                    v.put("headIndex", cl.headIndex());
                    v.put("headName", cl.headName().orElse(null));
                    v.put("\"index\"", cat.index());
                    v.put("score", cat.score());
                    v.put("categoryName", cat.categoryName());
                    v.put("displayName", cat.displayName());
                    c.enqueue(CLASSIFIER_TABLE, CLASSIFIER_TABLE, v);
                }
            }
        }
    }

    @Override
    public void onDestroy() {
        reading = false;
        if (record != null) {
            try { record.stop(); } catch (IllegalStateException ignored) { }
        }
        // record.stop palauttaa lukijan read-kutsun heti, joten lukija päättyy ja sulkee viimeisen tiedoston nopeasti.
        // Viisi sekuntia on vain yläraja pääsäikeen odotukselle, ei tavallinen kesto.
        if (reader != null) {
            try { reader.join(5000); } catch (InterruptedException ignored) { }
            reader = null;
        }
        if (record != null) {
            record.release();
            record = null;
        }
        if (classifier != null) {
            classifier.close();
            classifier = null;
        }
        recorder = null;
        running = false;
        super.onDestroy();
    }
}
