package fi.sujuvuusvilkku.app;

import android.annotation.SuppressLint;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.media.MediaRecorder;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.IBinder;
import android.util.Log;
import android.view.Surface;

import java.io.File;
import java.util.Collections;

/** Issue 24 kokeilu: camera-etualapalvelu, joka tallentaa 10 s videon äänen kanssa ja lopettaa. */
public class CameraService extends Service {
    private static final String TAG = KameraKokeilu.TAG;
    private HandlerThread thread;
    private Handler handler;
    private MediaRecorder recorder;
    private CameraDevice camera;
    private boolean started;

    @Override
    public IBinder onBind(Intent intent) { return null; }

    @SuppressLint("MissingPermission")
    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (started) return START_NOT_STICKY;
        started = true;
        NotificationManager nm = getSystemService(NotificationManager.class);
        nm.createNotificationChannel(new NotificationChannel("kamerapalvelu", "Kojelautakamera", NotificationManager.IMPORTANCE_LOW));
        Notification n = new Notification.Builder(this, "kamerapalvelu")
                .setSmallIcon(android.R.drawable.ic_menu_camera).setContentTitle("Kojelautakamera kokeilu").build();
        try {
            startForeground(2400, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA | ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE);
            Log.i(TAG, "startForeground ok");
        } catch (RuntimeException e) {
            Log.e(TAG, "startForeground epäonnistui", e);
            stopSelf();
            return START_NOT_STICKY;
        }
        thread = new HandlerThread("kamera");
        thread.start();
        handler = new Handler(thread.getLooper());
        try {
            CameraManager cm = getSystemService(CameraManager.class);
            String id = cm.getCameraIdList()[0];
            cm.openCamera(id, new CameraDevice.StateCallback() {
                @Override public void onOpened(CameraDevice d) { camera = d; Log.i(TAG, "kamera auki " + id); record(d); }
                @Override public void onDisconnected(CameraDevice d) { Log.e(TAG, "kamera irti"); finish(); }
                @Override public void onError(CameraDevice d, int error) { Log.e(TAG, "kameravirhe " + error); finish(); }
            }, handler);
        } catch (Exception e) {
            Log.e(TAG, "openCamera epäonnistui", e);
            finish();
        }
        return START_NOT_STICKY;
    }

    private void record(CameraDevice d) {
        try {
            File f = new File(getExternalFilesDir(null), "kojelautakamera-kokeilu-" + System.currentTimeMillis() + ".mp4");
            recorder = new MediaRecorder(this);
            recorder.setAudioSource(MediaRecorder.AudioSource.MIC);
            recorder.setVideoSource(MediaRecorder.VideoSource.SURFACE);
            recorder.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4);
            recorder.setOutputFile(f);
            recorder.setVideoEncoder(MediaRecorder.VideoEncoder.H264);
            recorder.setAudioEncoder(MediaRecorder.AudioEncoder.AAC);
            recorder.setVideoSize(1920, 1080);
            recorder.setVideoFrameRate(30);
            recorder.setVideoEncodingBitRate(8_000_000);
            recorder.prepare();
            Surface s = recorder.getSurface();
            d.createCaptureSession(Collections.singletonList(s), new CameraCaptureSession.StateCallback() {
                @Override public void onConfigured(CameraCaptureSession session) {
                    try {
                        CaptureRequest.Builder rb = d.createCaptureRequest(CameraDevice.TEMPLATE_RECORD);
                        rb.addTarget(s);
                        session.setRepeatingRequest(rb.build(), null, handler);
                        recorder.start();
                        Log.i(TAG, "tallennus alkoi " + f);
                        handler.postDelayed(() -> {
                            try { recorder.stop(); Log.i(TAG, "tallennus valmis " + f + " " + f.length() + " tavua"); }
                            catch (RuntimeException e) { Log.e(TAG, "stop epäonnistui", e); }
                            finish();
                        }, 10_000);
                    } catch (Exception e) { Log.e(TAG, "tallennus epäonnistui", e); finish(); }
                }
                @Override public void onConfigureFailed(CameraCaptureSession session) { Log.e(TAG, "istunto epäonnistui"); finish(); }
            }, handler);
        } catch (Exception e) {
            Log.e(TAG, "MediaRecorder epäonnistui", e);
            finish();
        }
    }

    private void finish() {
        if (recorder != null) { recorder.release(); recorder = null; }
        if (camera != null) { camera.close(); camera = null; }
        stopForeground(STOP_FOREGROUND_REMOVE);
        stopSelf();
    }

    @Override
    public void onDestroy() {
        if (thread != null) thread.quitSafely();
        super.onDestroy();
    }
}
