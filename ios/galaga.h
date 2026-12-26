// The game library, from src/ios.rs. Keep the two in step.
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct GvApp GvApp;
typedef struct GvQueue GvQueue;

// Buttons, as in src/pad.rs.
enum {
    GV_A = 1 << 0, GV_B = 1 << 1, GV_X = 1 << 2, GV_Y = 1 << 3,
    GV_LB = 1 << 4, GV_RB = 1 << 5, GV_LT = 1 << 6, GV_RT = 1 << 7,
    GV_BACK = 1 << 8, GV_START = 1 << 9, GV_L3 = 1 << 10, GV_R3 = 1 << 11,
    GV_UP = 1 << 12, GV_DOWN = 1 << 13, GV_LEFT = 1 << 14, GV_RIGHT = 1 << 15,
};

typedef struct {
    uint32_t buttons;
    uint32_t pad;  // 0 touch, 1 Xbox, 2 PlayStation, 3 Nintendo, 4 other
    float left[2];  // -1 to 1, right and up positive
    uint32_t tapped;
    int32_t tap[2];  // screen pixels
    uint32_t margin;  // pixels at the right to keep the radar out of
    uint32_t room[2];  // pixels at the top and bottom to leave free when tall
} GvInput;

enum { GV_PLAYING = 1, GV_MENU_OPEN = 2, GV_TALL = 4 };

GvApp *gv_open(const char *folder, char *error, size_t size);
bool gv_install_zip(const char *zip, const char *folder, char *error, size_t size);
int32_t gv_frame(GvApp *app, const GvInput *input, float dt, uint32_t w, uint32_t h, char *error, size_t size);
void gv_pause(GvApp *app);
const GvQueue *gv_queue(GvApp *app);
void gv_sound(const GvQueue *queue, float *out, uint32_t count);
bool gv_draw_test(uint32_t w, uint32_t h, char *error, size_t size);
