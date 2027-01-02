// What the Java side (`java/kbato/voxel/Native.java`) calls: a thin layer over
// the game library's functions, which the iPhone app uses too.
#include <jni.h>
#include <string.h>
#include "../ios/galaga.h"

static GvApp *app;
static const GvQueue *sound;
static char error[1024];

#define NATIVE(ret, name, ...) \
    JNIEXPORT ret JNICALL Java_kbato_voxel_Native_##name(JNIEnv *env, jclass cls, ##__VA_ARGS__)

/// Starts the game. Null if it runs, or else what was wrong with the ROMs,
/// which is empty if there were none.
NATIVE(jstring, open, jstring folder) {
    if (app) return NULL;
    error[0] = 0;
    const char *f = (*env)->GetStringUTFChars(env, folder, NULL);
    app = gv_open(f, error, sizeof error);
    (*env)->ReleaseStringUTFChars(env, folder, f);
    if (!app) return (*env)->NewStringUTF(env, error);
    sound = gv_queue(app);
    return NULL;
}

/// Keeps the ROMs in `zip` in `folder`. Null, or what was wrong.
NATIVE(jstring, install, jstring zip, jstring folder) {
    error[0] = 0;
    const char *z = (*env)->GetStringUTFChars(env, zip, NULL);
    const char *f = (*env)->GetStringUTFChars(env, folder, NULL);
    bool ok = gv_install_zip(z, f, error, sizeof error);
    (*env)->ReleaseStringUTFChars(env, zip, z);
    (*env)->ReleaseStringUTFChars(env, folder, f);
    return ok ? NULL : (*env)->NewStringUTF(env, error);
}

/// Runs and draws a frame. As `gv_frame`, with the reason for -1 in `error`.
NATIVE(jint, frame, jint buttons, jint pad, jfloat lx, jfloat ly, jfloat rx, jfloat ry, jboolean tapped, jint tap_x,
       jint tap_y, jint left, jint top, jint right, jint bottom, jfloat dt, jint w, jint h) {
    GvInput input = { .buttons = (uint32_t)buttons, .pad = (uint32_t)pad, .left = { lx, ly }, .tapped = tapped,
                       .tap = { tap_x, tap_y }, .margin = (uint32_t)right };
    return gv_frame(app, &input, dt, (uint32_t)w, (uint32_t)h, error, sizeof error);
}

NATIVE(jstring, error) { return (*env)->NewStringUTF(env, error); }

/// The system took the OpenGL context, and a new one is current.
NATIVE(void, lost) {
    if (app) gv_lost(app);
}

/// The app left the screen. Nothing may be drawing.
NATIVE(void, pause) {
    if (app) gv_pause(app);
}

/// The next `count` samples. Only one thread at a time may ask.
NATIVE(void, sound, jfloatArray out, jint count) {
    jfloat *samples = (*env)->GetFloatArrayElements(env, out, NULL);
    if (!samples) return;
    if (sound) gv_sound(sound, samples, (uint32_t)count);
    else memset(samples, 0, (size_t)count * sizeof *samples);
    (*env)->ReleaseFloatArrayElements(env, out, samples, 0);
}

/// Draws without ROMs, to check drawing in the emulator.
NATIVE(jboolean, drawTest, jint w, jint h) { return gv_draw_test((uint32_t)w, (uint32_t)h, error, sizeof error); }
