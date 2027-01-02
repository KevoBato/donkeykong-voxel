// The game library, from src/ios.rs. Keep the two in step.
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct DkvApp DkvApp;
typedef struct DkvQueue DkvQueue;

// Buttons, as in src/pad.rs.
enum {
    DKV_A = 1 << 0, DKV_B = 1 << 1, DKV_X = 1 << 2, DKV_Y = 1 << 3,
    DKV_LB = 1 << 4, DKV_RB = 1 << 5, DKV_LT = 1 << 6, DKV_RT = 1 << 7,
    DKV_BACK = 1 << 8, DKV_START = 1 << 9, DKV_L3 = 1 << 10, DKV_R3 = 1 << 11,
    DKV_UP = 1 << 12, DKV_DOWN = 1 << 13, DKV_LEFT = 1 << 14, DKV_RIGHT = 1 << 15,
};

typedef struct {
    uint32_t buttons;
    uint32_t pad;  // 0 touch, 1 Xbox, 2 PlayStation, 3 Nintendo, 4 other
    float left[2];  // -1 to 1, right and up positive
    uint32_t tapped;
    int32_t tap[2];  // screen pixels
    uint32_t margin;  // pixels at the right to keep the map out of
} DkvInput;

enum { DKV_PLAYING = 1, DKV_MENU_OPEN = 2 };

DkvApp *dkv_open(const char *folder, char *error, size_t size);
bool dkv_install_zip(const char *zip, const char *folder, char *error, size_t size);
int32_t dkv_frame(DkvApp *app, const DkvInput *input, float dt, uint32_t w, uint32_t h, char *error, size_t size);
void dkv_lost(DkvApp *app);
void dkv_pause(DkvApp *app);
const DkvQueue *dkv_queue(DkvApp *app);
void dkv_sound(const DkvQueue *queue, float *out, uint32_t count);
bool dkv_draw_test(uint32_t w, uint32_t h, char *error, size_t size);
