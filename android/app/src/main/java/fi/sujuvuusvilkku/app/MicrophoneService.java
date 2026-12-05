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
import android.os.Build;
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
 * Äänen luokittelu MediaPipe Audio Classifierilla, issue 18. Mikrofonin näytteet luokitellaan puhelimessa
 * YAMNet-mallilla ja hävitetään. Tauluun audio_classifier tallentuu vain luokat, yksi rivi luokkaa kohden ikkunassa.
 *
 * Etualapalvelun tyyppi on microphone. Android ei salli sen luomista taustalla: "you cannot create a `microphone`
 * foreground service while your app is in the background" (developer.android.com, fgs/restrictions-bg-start).
 * Siksi käynnistys taustalla, esimerkiksi automaattipäivityksen jälkeen, epäonnistuu ja näkyy tilarivillä.
 *
 * MediaPipe-ohje (developers.google.com/edge/mediapipe/solutions/audio/audio_classifier/android): tila
 * AUDIO_STREAM, tulokset resultListenerille, syöte classifyAsync(audioData, aikaleima).
 */
public class AudioClassifierService extends Service {

    static final String TABLE = "audio_classifier";
    private static final String TAG = "AudioClassifier";
    private static final String CHANNEL = "aanen_luokittelu";
    private static final int NOTIFICATION_ID = 18;
    /** YAMNetin syöte "1 x 15600" näytettä, ohjeen esimerkissä 16 kHz eli 0,975 s. Ikkunat eivät limity, issue 18. */
    static final int WINDOW = 15600;
    static final int SAMPLE_RATE = 16000;
    /** Ikkunan kesto millisekunteina, 15 600 / 16 000 s. */
    static final long WINDOW_MS = WINDOW * 1000L / SAMPLE_RATE;

    private AudioClassifier classifier;
    private AudioRecord record;
    private Thread reader;
    private volatile boolean running;

    static void start(Context context) {
        context.startForegroundService(new Intent(context, AudioClassifierService.class));
    }

    static void stop(Context context) {
        context.stopService(new Intent(context, AudioClassifierService.class));
    }

    @Override
    public IBinder onBind(Intent intent) { return null; }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (running) return START_NOT_STICKY;
        try {
            startForeground(NOTIFICATION_ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE);
        } catch (RuntimeException e) {
            // SecurityException ilman lupaa RECORD_AUDIO tai taustalta käynnistettynä.
            Log.w(TAG, "startForeground", e);
            problem("Äänen luokittelu: mikrofoni käynnistyy, kun sovellus on näkyvissä ja lupa on annettu");
            stopSelf();
            return START_NOT_STICKY;
        }
        try {
            startClassifier();
        } catch (RuntimeException e) {
            Log.w(TAG, "classifier", e);
            problem("Äänen luokittelu");
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    private static void problem(String text) {
        RaakadataCollector c = RaakadataPlugin.collector;
        if (c != null) c.problem(text);
    }

    private Notification notification() {
        NotificationManager nm = getSystemService(NotificationManager.class);
        nm.createNotificationChannel(new NotificationChannel(CHANNEL, "Äänen luokittelu", NotificationManager.IMPORTANCE_LOW));
        return new Notification.Builder(this, CHANNEL)
            .setSmallIcon(getApplicationInfo().icon)
            .setContentTitle("Äänen luokittelu")
            .setContentText("Mikrofonin ääni luokitellaan puhelimessa, ääntä ei tallenneta")
            .setOngoing(true)
            .build();
    }

    @SuppressLint("MissingPermission")
    private void startClassifier() {
        AudioClassifier.AudioClassifierOptions options = AudioClassifier.AudioClassifierOptions.builder()
            .setBaseOptions(BaseOptions.builder().setModelAssetPath("yamnet.tflite").build())
            .setRunningMode(RunningMode.AUDIO_STREAM)
            // Kaikki luokat, issue 18 päätös 2. Ei categoryDenylist-listaa, päätös 3.
            .setMaxResults(-1)
            .setResultListener(this::onResult)
            .setErrorListener(e -> Log.w(TAG, "classify", e))
            .build();
        classifier = AudioClassifier.createFromOptions(this, options);
        record = new AudioRecord(android.media.MediaRecorder.AudioSource.MIC, SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_FLOAT,
            Math.max(AudioRecord.getMinBufferSize(SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_FLOAT), WINDOW * 4));
        record.startRecording();
        running = true;
        reader = new Thread(this::readLoop, "aanen-luokittelu");
        reader.start();
    }

    private void readLoop() {
        AudioData data = AudioData.create(
            AudioData.AudioDataFormat.builder().setNumOfChannels(1).setSampleRate(SAMPLE_RATE).build(), WINDOW);
        float[] window = new float[WINDOW];
        while (running) {
            int read = 0;
            while (running && read < WINDOW) {
                int n = record.read(window, read, WINDOW - read, AudioRecord.READ_BLOCKING);
                if (n < 0) { running = false; break; }
                read += n;
            }
            if (!running) break;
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

    private void onResult(AudioClassifierResult result) {
        RaakadataCollector c = RaakadataPlugin.collector;
        if (c == null || !c.enabled(TABLE)) return;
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
                    v.put("index", cat.index());
                    v.put("score", cat.score());
                    v.put("categoryName", cat.categoryName());
                    v.put("displayName", cat.displayName());
                    c.enqueue(TABLE, TABLE, v);
                }
            }
        }
    }

    @Override
    public void onDestroy() {
        running = false;
        if (record != null) {
            try { record.stop(); } catch (IllegalStateException ignored) { }
            record.release();
            record = null;
        }
        if (reader != null) {
            try { reader.join(2000); } catch (InterruptedException ignored) { }
            reader = null;
        }
        if (classifier != null) {
            classifier.close();
            classifier = null;
        }
        super.onDestroy();
    }
}
