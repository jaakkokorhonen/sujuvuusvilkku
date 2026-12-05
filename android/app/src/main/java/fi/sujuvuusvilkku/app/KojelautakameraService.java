package fi.sujuvuusvilkku.app;

import android.annotation.SuppressLint;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.media.CamcorderProfile;
import android.media.MediaRecorder;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.IBinder;
import android.util.Log;
import android.view.Surface;

import java.io.File;
import java.util.Collections;

/**
 * Kojelautakameran etualapalvelu, tyypit camera ja microphone, issue 24. Takakamera tallentaa videon äänen kanssa yhteen
 * 1 Gt:n MP4-pätkiin, kunnes palvelu pysäytetään. Laatu on laitteen CamcorderProfile QUALITY_1080P, käyttäjä 5.12.2026: "1080p".
 */
public class KojelautakameraService extends Service {
    private static final String TAG = Kojelautakamera.TAG;
    private static final String CHANNEL = "kojelautakamera";
    private static final int NOTIFICATION_ID = 2400;

    /**
     * Tiedoston koko, jonka jälkeen tallennus jatkuu seuraavaan tiedostoon katkotta. Käyttäjä 5.12.2026: "joo tehdään
     * gigan pätkiä." MediaRecorder vaihtaa tiedostoa katkotta vain koon perusteella: setMaxFileSize ja setNextOutputFile
     * (developer.android.com, MediaRecorder). Issue 24, osio Pilkkominen.
     */
    static final long SPLIT_BYTES = 1_000_000_000L;

    /** Käynnissä oleva tallenne, jota poisto ei koske. */
    static volatile File current;

    private HandlerThread thread;
    private Handler handler;
    private MediaRecorder recorder;
    private CameraDevice camera;
    private CameraCaptureSession session;
    private boolean started;
    private boolean recording;

    @Override
    public IBinder onBind(Intent intent) { return null; }

    @SuppressLint("MissingPermission")
    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (started) return START_NOT_STICKY;
        started = true;
        getSystemService(NotificationManager.class).cancel(Kojelautakamera.START_NOTIFICATION_ID);
        NotificationManager nm = getSystemService(NotificationManager.class);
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
        thread = new HandlerThread("kojelautakamera");
        thread.start();
        handler = new Handler(thread.getLooper());
        try {
            CameraManager cm = getSystemService(CameraManager.class);
            String id = null;
            for (String c : cm.getCameraIdList()) {
                Integer facing = cm.getCameraCharacteristics(c).get(CameraCharacteristics.LENS_FACING);
                if (facing != null && facing == CameraCharacteristics.LENS_FACING_BACK) { id = c; break; }
            }
            if (id == null) throw new IllegalStateException("takakameraa ei löydy");
            final String cameraId = id;
            cm.openCamera(cameraId, new CameraDevice.StateCallback() {
                @Override public void onOpened(CameraDevice d) { camera = d; record(d, cameraId); }
                @Override public void onDisconnected(CameraDevice d) { Log.e(TAG, "kamera irrotettiin"); stopSelf(); }
                @Override public void onError(CameraDevice d, int error) { Log.e(TAG, "kameravirhe " + error); stopSelf(); }
            }, handler);
        } catch (Exception e) {
            Log.e(TAG, "kameran avaus epäonnistui", e);
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    private void record(CameraDevice d, String cameraId) {
        try {
            File f = newFile();
            CamcorderProfile p = CamcorderProfile.get(Integer.parseInt(cameraId), CamcorderProfile.QUALITY_1080P);
            recorder = new MediaRecorder(this);
            recorder.setAudioSource(MediaRecorder.AudioSource.MIC);
            recorder.setVideoSource(MediaRecorder.VideoSource.SURFACE);
            recorder.setProfile(p);
            recorder.setOutputFile(f);
            recorder.setMaxFileSize(SPLIT_BYTES);
            recorder.setOnInfoListener((mr, what, extra) -> {
                if (what == MediaRecorder.MEDIA_RECORDER_INFO_MAX_FILESIZE_APPROACHING) {
                    try {
                        next = newFile();
                        mr.setNextOutputFile(next);
                    } catch (Exception e) { Log.e(TAG, "seuraavan tiedoston asetus epäonnistui", e); }
                } else if (what == MediaRecorder.MEDIA_RECORDER_INFO_NEXT_OUTPUT_FILE_STARTED) {
                    Log.i(TAG, "pätkä valmis " + (current != null ? current.getName() + " " + current.length() + " tavua" : "") + ", seuraava " + (next != null ? next.getName() : ""));
                    current = next;
                } else if (what == MediaRecorder.MEDIA_RECORDER_INFO_MAX_FILESIZE_REACHED) {
                    Log.e(TAG, "kokoraja täyttyi ilman seuraavaa tiedostoa, tallennus pysähtyi");
                    stopSelf();
                }
            });
            recorder.prepare();
            Surface s = recorder.getSurface();
            d.createCaptureSession(Collections.singletonList(s), new CameraCaptureSession.StateCallback() {
                @Override public void onConfigured(CameraCaptureSession cs) {
                    try {
                        session = cs;
                        CaptureRequest.Builder rb = d.createCaptureRequest(CameraDevice.TEMPLATE_RECORD);
                        rb.addTarget(s);
                        cs.setRepeatingRequest(rb.build(), null, handler);
                        recorder.start();
                        recording = true;
                        current = f;
                        Log.i(TAG, "tallennus alkoi " + f.getName() + " " + p.videoFrameWidth + "x" + p.videoFrameHeight);
                    } catch (Exception e) { Log.e(TAG, "tallennuksen aloitus epäonnistui", e); stopSelf(); }
                }
                @Override public void onConfigureFailed(CameraCaptureSession cs) { Log.e(TAG, "kameraistunto epäonnistui"); stopSelf(); }
            }, handler);
        } catch (Exception e) {
            Log.e(TAG, "MediaRecorder epäonnistui", e);
            stopSelf();
        }
    }

    private volatile File next;

    private File newFile() {
        File dir = Kojelautakamera.dir(this);
        dir.mkdirs();
        return new File(dir, System.currentTimeMillis() + ".mp4");
    }

    @Override
    public void onDestroy() {
        Handler h = handler;
        if (h != null) h.post(this::release);
        else release();
        super.onDestroy();
    }

    private void release() {
        if (recorder != null) {
            if (recording) {
                try { recorder.stop(); } catch (RuntimeException e) { Log.e(TAG, "tallennuksen lopetus epäonnistui", e); }
                Log.i(TAG, "tallennus päättyi " + (current != null ? current.getName() + " " + current.length() + " tavua" : ""));
            }
            recorder.release();
            recorder = null;
        }
        recording = false;
        current = null;
        if (session != null) { session.close(); session = null; }
        if (camera != null) { camera.close(); camera = null; }
        if (thread != null) thread.quitSafely();
    }
}
