#ifndef DOKIDOKI_CORE_H
#define DOKIDOKI_CORE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

static const uint32_t DOKI_PHASE_IDLE = 0;
static const uint32_t DOKI_PHASE_FOCUSING = 1;
static const uint32_t DOKI_PHASE_MICRO_BREAK = 2;
static const uint32_t DOKI_PHASE_LONG_REST = 3;
static const uint32_t DOKI_PHASE_PAUSED = 4;

static const uint32_t DOKI_EVENT_NONE = 0;
static const uint32_t DOKI_EVENT_MICRO_BREAK_START = 1;
static const uint32_t DOKI_EVENT_MICRO_BREAK_END = 2;
static const uint32_t DOKI_EVENT_FOCUS_END = 3;
static const uint32_t DOKI_EVENT_REST_END = 4;

static const uint32_t DOKI_ALGO_FLOW_RHYTHM = 0;
static const uint32_t DOKI_ALGO_TRUE_RANDOM = 1;

static const uint32_t DOKI_PRESET_WARM_BOWL = 0;
static const uint32_t DOKI_PRESET_WATER_DROP = 1;
static const uint32_t DOKI_PRESET_SOFT_MARIMBA = 2;

static const uint32_t DOKI_CUE_MICRO_START = 0;
static const uint32_t DOKI_CUE_MICRO_END = 1;
static const uint32_t DOKI_CUE_SESSION_DONE = 2;

typedef struct DokiEngine DokiEngine;

typedef struct DokiConfig {
    uint32_t focus_minutes;
    uint32_t rest_minutes;
    uint32_t min_interval_sec;
    uint32_t max_interval_sec;
    uint32_t micro_break_sec;
    uint32_t algorithm;
    uint32_t sound_preset;
    float volume;
    bool muted;
    bool auto_rest;
    bool show_hud;
    bool show_seconds_in_menubar;
} DokiConfig;

typedef struct DokiSnapshot {
    uint32_t phase;
    uint32_t paused_from_phase;
    uint64_t session_elapsed_sec;
    uint64_t session_remaining_sec;
    uint32_t micro_remaining_sec;
    uint32_t micro_total_sec;
    uint32_t session_micro_count;
    uint32_t today_micro_count;
    uint64_t today_focus_sec;
    bool is_infinite;
    uint32_t last_event;
} DokiSnapshot;

typedef struct DokiByteBuffer {
    uint8_t *data;
    size_t len;
} DokiByteBuffer;

DokiEngine *doki_engine_new(const char *config_path);
void doki_engine_free(DokiEngine *engine);
void doki_flush_stats(DokiEngine *engine);

DokiConfig doki_get_config(const DokiEngine *engine);
void doki_set_config(DokiEngine *engine, DokiConfig config);

void doki_start_focus(DokiEngine *engine);
void doki_pause(DokiEngine *engine);
void doki_resume(DokiEngine *engine);
void doki_stop(DokiEngine *engine);
void doki_skip_rest(DokiEngine *engine);
void doki_trigger_micro_break_now(DokiEngine *engine);

DokiSnapshot doki_tick(DokiEngine *engine);
DokiSnapshot doki_snapshot(const DokiEngine *engine);

DokiByteBuffer doki_synth_cue_wav(uint32_t preset, uint32_t cue);
void doki_free_buffer(DokiByteBuffer buf);

#ifdef __cplusplus
}
#endif

#endif /* DOKIDOKI_CORE_H */
