// x264-kääre kojelautakameralle, issue 24: häviötön H.264, käyttäjä 5.12.2026 "H.264 -qp 0, x264 veryfast, MP4".
// Kamera antaa YUV_420_888-kuvat, jotka kopioidaan I420-muotoon ja koodataan vakiokvantisoinnilla 0.
#include <jni.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <x264.h>

typedef struct {
    x264_t *enc;
    x264_picture_t pic;
    int w, h;
} Kooderi;

JNIEXPORT jlong JNICALL
Java_fi_sujuvuusvilkku_app_X264_open(JNIEnv *env, jclass cls, jint w, jint h, jint fps) {
    x264_param_t p;
    if (x264_param_default_preset(&p, "veryfast", NULL) < 0) return 0;
    p.i_width = w;
    p.i_height = h;
    p.i_csp = X264_CSP_I420;
    p.i_fps_num = fps;
    p.i_fps_den = 1;
    // Aikaleimat mikrosekunteina kameran kuvista.
    p.b_vfr_input = 1;
    p.i_timebase_num = 1;
    p.i_timebase_den = 1000000;
    p.rc.i_rc_method = X264_RC_CQP;
    p.rc.i_qp_constant = 0;
    // Annex B -alkukoodit, kuten MediaCodecin AVC-ulostulo, jonka MediaMuxer ottaa vastaan.
    p.b_annexb = 1;
    p.b_repeat_headers = 0;
    Kooderi *k = calloc(1, sizeof(Kooderi));
    if (!k) return 0;
    k->enc = x264_encoder_open(&p);
    if (!k->enc) { free(k); return 0; }
    if (x264_picture_alloc(&k->pic, X264_CSP_I420, w, h) < 0) { x264_encoder_close(k->enc); free(k); return 0; }
    k->w = w;
    k->h = h;
    return (jlong)(intptr_t)k;
}

/** SPS (which 0) tai PPS (which 1) alkukoodeineen. */
JNIEXPORT jbyteArray JNICALL
Java_fi_sujuvuusvilkku_app_X264_header(JNIEnv *env, jclass cls, jlong h, jint which) {
    Kooderi *k = (Kooderi *)(intptr_t)h;
    x264_nal_t *nal;
    int n;
    if (x264_encoder_headers(k->enc, &nal, &n) < 0) return NULL;
    int type = which == 0 ? NAL_SPS : NAL_PPS;
    for (int i = 0; i < n; i++) {
        if (nal[i].i_type == type) {
            jbyteArray a = (*env)->NewByteArray(env, nal[i].i_payload);
            (*env)->SetByteArrayRegion(env, a, 0, nal[i].i_payload, (jbyte *)nal[i].p_payload);
            return a;
        }
    }
    return NULL;
}

static jint ulos(JNIEnv *env, x264_nal_t *nal, int n, int size, x264_picture_t *po, jobject out, jlongArray info) {
    if (size <= 0) return size;
    uint8_t *dst = (*env)->GetDirectBufferAddress(env, out);
    jlong cap = (*env)->GetDirectBufferCapacity(env, out);
    if (size > cap) return -2;
    // NAL-yksiköt ovat x264:n puskurissa peräkkäin.
    memcpy(dst, nal[0].p_payload, size);
    jlong v[3] = { po->i_pts, po->i_dts, po->b_keyframe };
    (*env)->SetLongArrayRegion(env, info, 0, 3, v);
    return size;
}

/**
 * Koodaa yhden kuvan. Palauttaa ulostulon koon, 0 jos kooderi pidättää kuvaa, ja negatiivisen virheessä.
 * info saa ulostulon pts:n, dts:n ja avainkuvatiedon.
 */
JNIEXPORT jint JNICALL
Java_fi_sujuvuusvilkku_app_X264_encode(JNIEnv *env, jclass cls, jlong h,
        jobject y, jint yStride, jobject u, jobject v, jint uvStride, jint uvPixel,
        jlong ptsUs, jboolean idr, jobject out, jlongArray info) {
    Kooderi *k = (Kooderi *)(intptr_t)h;
    uint8_t *ys = (*env)->GetDirectBufferAddress(env, y);
    uint8_t *us = (*env)->GetDirectBufferAddress(env, u);
    uint8_t *vs = (*env)->GetDirectBufferAddress(env, v);
    for (int r = 0; r < k->h; r++) memcpy(k->pic.img.plane[0] + r * k->pic.img.i_stride[0], ys + r * yStride, k->w);
    int cw = k->w / 2, ch = k->h / 2;
    for (int r = 0; r < ch; r++) {
        uint8_t *du = k->pic.img.plane[1] + r * k->pic.img.i_stride[1];
        uint8_t *dv = k->pic.img.plane[2] + r * k->pic.img.i_stride[2];
        uint8_t *su = us + r * uvStride, *sv = vs + r * uvStride;
        if (uvPixel == 1) { memcpy(du, su, cw); memcpy(dv, sv, cw); }
        else for (int c = 0; c < cw; c++) { du[c] = su[c * uvPixel]; dv[c] = sv[c * uvPixel]; }
    }
    k->pic.i_pts = ptsUs;
    k->pic.i_type = idr ? X264_TYPE_IDR : X264_TYPE_AUTO;
    x264_nal_t *nal;
    int n;
    x264_picture_t po;
    int size = x264_encoder_encode(k->enc, &nal, &n, &k->pic, &po);
    return ulos(env, nal, n, size, &po, out, info);
}

/** Pidätetyt kuvat lopussa. Palauttaa 0, kun kaikki on annettu. */
JNIEXPORT jint JNICALL
Java_fi_sujuvuusvilkku_app_X264_flush(JNIEnv *env, jclass cls, jlong h, jobject out, jlongArray info) {
    Kooderi *k = (Kooderi *)(intptr_t)h;
    if (!x264_encoder_delayed_frames(k->enc)) return 0;
    x264_nal_t *nal;
    int n;
    x264_picture_t po;
    int size = x264_encoder_encode(k->enc, &nal, &n, NULL, &po);
    return ulos(env, nal, n, size, &po, out, info);
}

JNIEXPORT void JNICALL
Java_fi_sujuvuusvilkku_app_X264_close(JNIEnv *env, jclass cls, jlong h) {
    Kooderi *k = (Kooderi *)(intptr_t)h;
    x264_picture_clean(&k->pic);
    x264_encoder_close(k->enc);
    free(k);
}
