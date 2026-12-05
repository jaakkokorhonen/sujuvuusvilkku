package fi.sujuvuusvilkku.app;

import android.annotation.SuppressLint;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.graphics.ImageFormat;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.AudioTimestamp;
import android.media.CamcorderProfile;
import android.media.Image;
import android.media.ImageReader;
import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaFormat;
import android.media.MediaMuxer;
import android.media.MediaRecorder;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.IBinder;
import android.os.SystemClock;
import android.util.Log;
import android.util.Range;

import java.io.File;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.util.Collections;

/**
 * Kojelautakameran etualapalvelu, tyypit camera ja microphone, issue 24. Takakameran 1080p-kuva koodataan häviöttömästi
 * x264:llä ja ääni AAC:nä MP4-tiedostoihin. Käyttäjä 5.12.2026: "H.264 -qp 0, x264 veryfast, MP4 ratkaisee meidän
 * tarpeen". Uusi tiedosto alkaa avainkuvasta, kun edellinen on 1 Gt, käyttäjä 5.12.2026: "joo tehdään gigan pätkiä."
 */
public class KojelautakameraService extends Service {
    private static final String TAG = Kojelautakamera.TAG;
    private static final String CHANNEL = "kojelautakamera";
    private static final int NOTIFICATION_ID = 2400;
    static final long SPLIT_BYTES = 1_000_000_000L;
    private static final int WIDTH = 1920, HEIGHT = 1080, FPS = 30;

    /** Käynnissä oleva tallenne, jota poisto ei koske. */
    static volatile File current;

    private HandlerThread cameraThread, encoderThread;
    private Handler cameraHandler, encoderHandler;
    private CameraDevice camera;
    private CameraCaptureSession session;
    private ImageReader reader;
    private long x264;
    private ByteBuffer nalOut;
    private final long[] info = new long[3];
    private boolean started;
    private volatile boolean stopping;
    private Thread audioThread;

    // Muxer: säikeet kooderi ja ääni kirjoittavat saman lukon alla.
    private final Object muxLock = new Object();
    private MediaMuxer muxer;
    private MediaFormat videoFormat, audioFormat;
    private int videoTrack = -1, audioTrack = -1;
    private long written;
    private boolean splitWanted, idrWanted = true;
    private long baseUs = -1;
    private long frames, firstFrameMs, droppedBeforeStart;

    @Override
    public IBinder onBind(Intent intent) { return null; }

    @SuppressLint("MissingPermission")
    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (started) return START_NOT_STICKY;
        started = true;
        NotificationManager nm = getSystemService(NotificationManager.class);
        nm.cancel(Kojelautakamera.START_NOTIFICATION_ID);
        nm.createNotificationChannel(new NotificationChannel(CHANNEL, "Kojelautakamera", NotificationManager.IMPORTANCE_LOW));
        Notification n = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_menu_camera).setContentTitle("Kojelautakamera tallentaa").build();
        try {
            startForeground(NOTIFICATION_ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA | ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE);
        } catch (RuntimeException e) {
            // SecurityException ilman lupia CAMERA ja RECORD_AUDIO tai taustalta käynnistettynä.
            Log.e(TAG, "startForeground epäonnistui", e);
            stopSelf();
            return START_NOT_STICKY;
        }
        cameraThread = new HandlerThread("kamera");
        cameraThread.start();
        cameraHandler = new Handler(cameraThread.getLooper());
        encoderThread = new HandlerThread("x264");
        encoderThread.start();
        encoderHandler = new Handler(encoderThread.getLooper());
        try {
            x264 = X264.open(WIDTH, HEIGHT, FPS);
            if (x264 == 0) throw new IllegalStateException("x264 ei avautunut");
            nalOut = ByteBuffer.allocateDirect(WIDTH * HEIGHT * 3);
            videoFormat = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, WIDTH, HEIGHT);
            videoFormat.setByteBuffer("csd-0", ByteBuffer.wrap(X264.header(x264, 0)));
            videoFormat.setByteBuffer("csd-1", ByteBuffer.wrap(X264.header(x264, 1)));
            videoFormat.setInteger(MediaFormat.KEY_FRAME_RATE, FPS);
            startAudio();
            openCamera();
        } catch (Throwable e) {
            Log.e(TAG, "käynnistys epäonnistui", e);
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    @SuppressLint("MissingPermission")
    private void openCamera() throws Exception {
        CameraManager cm = getSystemService(CameraManager.class);
        String id = null;
        for (String c : cm.getCameraIdList()) {
            Integer facing = cm.getCameraCharacteristics(c).get(CameraCharacteristics.LENS_FACING);
            if (facing != null && facing == CameraCharacteristics.LENS_FACING_BACK) { id = c; break; }
        }
        if (id == null) throw new IllegalStateException("takakameraa ei löydy");
        // Äänen aikaleimat ovat elapsedRealtime-kelloa. Kuvien kello on sama vain, jos lähde on REALTIME.
        Integer src = cm.getCameraCharacteristics(id).get(CameraCharacteristics.SENSOR_INFO_TIMESTAMP_SOURCE);
        Log.i(TAG, "kuvien aikaleiman lähde " + (src != null && src == CameraCharacteristics.SENSOR_INFO_TIMESTAMP_SOURCE_REALTIME ? "REALTIME" : "UNKNOWN"));
        reader = ImageReader.newInstance(WIDTH, HEIGHT, ImageFormat.YUV_420_888, 4);
        reader.setOnImageAvailableListener(r -> encodeNext(), encoderHandler);
        cm.openCamera(id, new CameraDevice.StateCallback() {
            @Override public void onOpened(CameraDevice d) { camera = d; startSession(d); }
            @Override public void onDisconnected(CameraDevice d) { Log.e(TAG, "kamera irrotettiin"); stopSelf(); }
            @Override public void onError(CameraDevice d, int error) { Log.e(TAG, "kameravirhe " + error); stopSelf(); }
        }, cameraHandler);
    }

    private void startSession(CameraDevice d) {
        try {
            d.createCaptureSession(Collections.singletonList(reader.getSurface()), new CameraCaptureSession.StateCallback() {
                @Override public void onConfigured(CameraCaptureSession cs) {
                    try {
                        session = cs;
                        CaptureRequest.Builder rb = d.createCaptureRequest(CameraDevice.TEMPLATE_RECORD);
                        rb.addTarget(reader.getSurface());
                        rb.set(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, new Range<>(FPS, FPS));
                        cs.setRepeatingRequest(rb.build(), null, cameraHandler);
                        Log.i(TAG, "kamera käynnissä " + WIDTH + "x" + HEIGHT + " " + FPS + " fps, x264 qp 0 veryfast");
                    } catch (Exception e) { Log.e(TAG, "kameran aloitus epäonnistui", e); stopSelf(); }
                }
                @Override public void onConfigureFailed(CameraCaptureSession cs) { Log.e(TAG, "kameraistunto epäonnistui"); stopSelf(); }
            }, cameraHandler);
        } catch (Exception e) {
            Log.e(TAG, "kameraistunto epäonnistui", e);
            stopSelf();
        }
    }

    /** Kooderisäie. Kuvat jonottavat ImageReaderissa, joten hidas koodaus pudottaa kameran kuvia. */
    private void encodeNext() {
        Image img;
        try { img = reader.acquireNextImage(); } catch (IllegalStateException e) { return; }
        if (img == null) return;
        try {
            if (stopping || x264 == 0) return;
            long ptsUs = img.getTimestamp() / 1000;
            synchronized (muxLock) {
                if (baseUs < 0) baseUs = ptsUs;
            }
            if (frames == 0) firstFrameMs = SystemClock.elapsedRealtime();
            Image.Plane[] p = img.getPlanes();
            boolean idr;
            synchronized (muxLock) { idr = idrWanted || splitWanted; idrWanted = false; }
            int size = X264.encode(x264, p[0].getBuffer(), p[0].getRowStride(), p[1].getBuffer(), p[2].getBuffer(),
                    p[1].getRowStride(), p[1].getPixelStride(), ptsUs - baseUs, idr, nalOut, info);
            frames++;
            if (size > 0) writeVideo(size);
            else if (size < 0) Log.e(TAG, "x264 virhe " + size);
        } finally {
            img.close();
        }
    }

    private void writeVideo(int size) {
        boolean key = info[2] != 0;
        synchronized (muxLock) {
            if (key && splitWanted) { closeMuxer(); splitWanted = false; }
            if (muxer == null) {
                if (!key || audioFormat == null) { droppedBeforeStart++; idrWanted = true; return; }
                openMuxer();
            }
            MediaCodec.BufferInfo bi = new MediaCodec.BufferInfo();
            nalOut.position(0).limit(size);
            bi.set(0, size, info[0], key ? MediaCodec.BUFFER_FLAG_KEY_FRAME : 0);
            muxer.writeSampleData(videoTrack, nalOut, bi);
            nalOut.clear();
            written += size;
            if (written >= SPLIT_BYTES) splitWanted = true;
        }
    }

    private void openMuxer() {
        File dir = Kojelautakamera.dir(this);
        dir.mkdirs();
        File f = new File(dir, System.currentTimeMillis() + ".mp4");
        try {
            muxer = new MediaMuxer(f.getPath(), MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
            videoTrack = muxer.addTrack(videoFormat);
            audioTrack = muxer.addTrack(audioFormat);
            muxer.start();
            written = 0;
            current = f;
            Log.i(TAG, "tiedosto alkoi " + f.getName());
        } catch (IOException | RuntimeException e) {
            Log.e(TAG, "MediaMuxer epäonnistui", e);
            muxer = null;
            stopSelf();
        }
    }

    private void closeMuxer() {
        if (muxer == null) return;
        try { muxer.stop(); } catch (RuntimeException e) { Log.e(TAG, "MediaMuxerin lopetus epäonnistui", e); }
        muxer.release();
        muxer = null;
        File f = current;
        if (f != null) Log.i(TAG, "tiedosto valmis " + f.getName() + " " + f.length() + " tavua");
    }

    /** Ääni CamcorderProfile 1080p:n arvoilla AAC:ksi, kuten MediaRecorderin aikaan. */
    @SuppressLint("MissingPermission")
    private void startAudio() throws IOException {
        CamcorderProfile prof = CamcorderProfile.get(CamcorderProfile.QUALITY_1080P);
        int rate = prof.audioSampleRate, ch = prof.audioChannels;
        int chMask = ch == 2 ? AudioFormat.CHANNEL_IN_STEREO : AudioFormat.CHANNEL_IN_MONO;
        int min = AudioRecord.getMinBufferSize(rate, chMask, AudioFormat.ENCODING_PCM_16BIT);
        AudioRecord rec = new AudioRecord(MediaRecorder.AudioSource.MIC, rate, chMask, AudioFormat.ENCODING_PCM_16BIT, min * 4);
        MediaFormat af = MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_AAC, rate, ch);
        af.setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC);
        af.setInteger(MediaFormat.KEY_BIT_RATE, prof.audioBitRate);
        MediaCodec aac = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_AAC);
        aac.configure(af, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
        audioThread = new Thread(() -> runAudio(rec, aac, rate, ch), "aani");
        audioThread.start();
    }

    private void runAudio(AudioRecord rec, MediaCodec aac, int rate, int ch) {
        aac.start();
        rec.startRecording();
        long readFrames = 0;
        AudioTimestamp ts = new AudioTimestamp();
        MediaCodec.BufferInfo bi = new MediaCodec.BufferInfo();
        try {
            while (true) {
                boolean end = stopping;
                int in = aac.dequeueInputBuffer(10_000);
                if (in >= 0) {
                    ByteBuffer b = aac.getInputBuffer(in);
                    int n = end ? 0 : rec.read(b, b.capacity());
                    // Aikaleima samalla kellolla kuin kameran kuvat, elapsedRealtime.
                    long pts;
                    if (rec.getTimestamp(ts, AudioTimestamp.TIMEBASE_BOOTTIME) == AudioRecord.SUCCESS) {
                        pts = (ts.nanoTime + (readFrames - ts.framePosition) * 1_000_000_000L / rate) / 1000;
                    } else {
                        pts = SystemClock.elapsedRealtimeNanos() / 1000;
                    }
                    if (n > 0) readFrames += n / (2 * ch);
                    aac.queueInputBuffer(in, 0, Math.max(n, 0), pts, end ? MediaCodec.BUFFER_FLAG_END_OF_STREAM : 0);
                }
                int out;
                while ((out = aac.dequeueOutputBuffer(bi, 0)) >= 0 || out == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                    if (out == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                        synchronized (muxLock) { audioFormat = aac.getOutputFormat(); }
                        continue;
                    }
                    if ((bi.flags & MediaCodec.BUFFER_FLAG_CODEC_CONFIG) == 0 && bi.size > 0) {
                        synchronized (muxLock) {
                            if (muxer != null && baseUs >= 0 && bi.presentationTimeUs >= baseUs) {
                                ByteBuffer b = aac.getOutputBuffer(out);
                                MediaCodec.BufferInfo w = new MediaCodec.BufferInfo();
                                w.set(bi.offset, bi.size, bi.presentationTimeUs - baseUs, bi.flags);
                                muxer.writeSampleData(audioTrack, b, w);
                                written += bi.size;
                            }
                        }
                    }
                    boolean eos = (bi.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0;
                    aac.releaseOutputBuffer(out, false);
                    if (eos) return;
                }
            }
        } catch (RuntimeException e) {
            Log.e(TAG, "äänen tallennus epäonnistui", e);
        } finally {
            rec.stop();
            rec.release();
            aac.stop();
            aac.release();
        }
    }

    @Override
    public void onDestroy() {
        stopping = true;
        if (session != null) { session.close(); session = null; }
        if (camera != null) { camera.close(); camera = null; }
        Handler h = encoderHandler;
        if (h != null) h.post(this::finishEncoder);
        else finishEncoder();
        if (cameraThread != null) cameraThread.quitSafely();
        super.onDestroy();
    }

    /** Pidätetyt kuvat tiedostoon, ääni loppuun ja tiedosto kiinni. */
    private void finishEncoder() {
        if (x264 != 0) {
            int size;
            while ((size = X264.flush(x264, nalOut, info)) > 0) writeVideo(size);
            X264.close(x264);
            x264 = 0;
        }
        if (audioThread != null) {
            try { audioThread.join(2000); } catch (InterruptedException ignored) {}
        }
        long ms = SystemClock.elapsedRealtime() - firstFrameMs;
        if (frames > 0) Log.i(TAG, String.format("koodattu %d kuvaa %.1f s, %.1f kuvaa/s, alusta pudotettu %d",
                frames, ms / 1000.0, frames * 1000.0 / ms, droppedBeforeStart));
        synchronized (muxLock) { closeMuxer(); }
        current = null;
        if (reader != null) { reader.close(); reader = null; }
        if (encoderThread != null) encoderThread.quitSafely();
    }
}
