package fi.sujuvuusvilkku.app;

import java.nio.ByteBuffer;

/** x264-kooderin JNI-rajapinta, issue 24. Toteutus tiedostossa src/main/cpp/x264jni.c. */
final class X264 {
    static { System.loadLibrary("x264jni"); }

    private X264() {}

    static native long open(int width, int height, int fps);
    static native byte[] header(long handle, int which);
    static native int encode(long handle, ByteBuffer y, int yStride, ByteBuffer u, ByteBuffer v, int uvStride, int uvPixel,
                             long ptsUs, boolean idr, ByteBuffer out, long[] info);
    static native int flush(long handle, ByteBuffer out, long[] info);
    static native void close(long handle);
}
